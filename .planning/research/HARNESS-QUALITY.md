# Harness Quality Research — What Measurably Improves Coding-Agent Success

**Project:** `open-build` (Rust TUI coding agent, fork of grok-build)
**Researched:** 2026-12-11
**Scope:** Evidence-backed harness features for repo-scale software tasks: planning, verification, context engineering, tool design, multi-agent orchestration, and evaluation methodology, ending in a ranked backlog for a Rust TUI agent that already has an eval harness.
**Method:** Primary papers and engineering posts fetched directly where possible; secondary summaries used only for direction and marked LOW confidence. Every number below carries a source ID and a confidence tier. Nothing here is a benchmark claim about `open-build` itself — the current 21-task harness is at ceiling and cannot measure most of these effects (see §1).

**Confidence key:** HIGH = multiple independent primary sources agree; MEDIUM = one primary source fetched and internally consistent, or several secondary sources agree; LOW = single source, secondary summary, or unreplicated 2026 result. LOW findings are directions to test, not facts to build on.

---

## 0. Executive summary

1. **The measurement problem is the first feature.** `scripts/evals/` has 21 small single-repo-creating tasks (1–3 files, Python/shell), and both DeepSeek models pass 63/63 [TUNING.md]. That is a ceiling, so every E3 "no win" result measured cost at fixed correctness, not whether the feature helps hard work. The highest-return harness investment is a harder, process-aware eval suite, not another prompt tweak.
2. **Deterministic verification is the strongest quality lever with the best evidence.** Across trajectory studies, 10.7% of passing SWE-bench runs are "lucky passes" with missing verification, and 60–69% of capable-model failures reach and edit the correct functions before breaking them. A test/lint/build gate at stop time, plus a checkpoint on green, addresses both failure modes [S18, S19, S20, S15].
3. **Mask old tool output before summarizing.** Observation masking matches or beats LLM summarization at roughly half the cost (−52.7%), and a hybrid (mask during the turn, summarize as a last resort) is another 7% cheaper than masking alone [S9]. `open-build` already has strong two-pass compaction, but the cheapest layer — clearing stale raw tool results — should be the first move, not the last.
4. **Planning is conditional, not universal.** Task-informed planning at a 24k-token ceiling beats direct execution by 29.6pp; at 12k it loses by ~10pp, and an information-starved planner loses by 23pp. Plan for long, multi-file tasks with the issue text in hand; skip it for short fixes [S3].
5. **Edit format is a model-specific harness knob with large effects.** Content-anchored edits fail loudly; line-number edits fail silently (99.1% of files corrupted by a one-line shift). Aider's unified-diff switch moved GPT-4 Turbo from 20% to 61%; a 16-model harness experiment reports 6.7%→68.3% for one model from format alone. `open-build` already ships `search_replace`, `apply_patch`, and `hashline`; the gap is measurement and automatic per-model selection [S4, S7, S8].
6. **Multi-agent fan-out is a token-scaling strategy, not a coding strategy.** Anthropic's research system gains 90.2% over a single agent but costs ~15× chat tokens and is explicitly a poor fit for tightly coupled coding. Parallel writers on contradictory tasks collapse from a 62% single-agent oracle to ~16%, with 98% of failures producing merge conflicts. Use subagents for read-only exploration and clean-context review; keep one writer [S11, S14, S25].
7. **Clean-context adversarial review beats same-context self-review.** Models reliably praise their own work [S13]; a reviewer with a fresh context, the task, the diff, and the ability to run checks is the pattern that survives [S12, S13, S14]. `open-build` has this only inside `/goal`; it should exist for ordinary large changes too.
8. **Evaluation must be paired, repeated, and process-aware.** Scaffold choice alone moves a model by up to 29.8pp; at 500 tasks only ~8pp is detectable unpaired, and repository clustering cuts effective degrees of freedom to ~3.3. Report paired deltas, multiple seeds, and process quality — not a single pass rate [S23, S24, S30].
9. **The current E3 "rejections" should be re-run, not treated as settled.** E3a (shorter prompt), E3b (apply_patch), and E3d (verification rules) were tested on tasks where both arms already passed. They are cost results. On a harder suite they may reverse — especially E3b, where the evidence for model-specific edit formats is strong [TUNING.md, S4, S7].
10. **Do not build: parallel write agents without declared scopes, a vector-embedding code index, a giant auto-generated AGENTS.md, or prompt-only "verify your work" rules.** The evidence is neutral-to-negative for each as a default [S11, S14, S16, S25, S27, S29].

---

## 1. The measurement problem comes first

### 1.1 What the current harness can and cannot see

`scripts/evals/` runs 21 tasks across fresh scratch repos and a fresh `$HOME`, records pass/fail, wall time, tokens, cache hit rate, reasoning tokens, turns, and estimated cost, and validates every fixture both ways. That is good discipline. But:

- **Difficulty:** every task is 1–3 files, and 20 of 21 are Python; 1 is shell. There is no Rust task, no multi-crate task, no task requiring more than a handful of turns.
- **Ceiling:** both `deepseek-v4-pro` and `deepseek-flash` pass 63/63 across 3 runs. Pass rate cannot discriminate.
- **Process:** the record captures the final checks and a git diffstat, but not tool-call errors, edit-application failures, tests run, verification commands, turns after the first correct patch, compactions, or a trajectory. [TUNING.md, `scripts/evals/harness.py`]
- **Statistics:** 3 runs per task, no confidence intervals, no paired analysis, no held-out set. A 1–3pp difference is noise on 21 tasks.

The E3 log is honest about this: "The task set is at ceiling (100% for every arm), so these results measure cost at fixed correctness; a harder task set is needed to tune for pass rate." The roadmap should treat that sentence as the blocking dependency for every quality claim.

### 1.2 The measurement stack to build (rank 1 in §9)

**A. Tiered task suite.**

| Tier | Shape | Purpose | Count |
|---|---|---|---|
| L1 regression | Existing 21 tasks | Cost/regression guard; fast | 21 |
| L2 repo-scale | 5–15 files, hidden tests, one language per task (Rust first) | Real coding quality | 12–20 |
| L3 long-horizon | 15–40 turns, requires planning, compaction, and multiple checks | Planning/context/verification | 8–12 |
| L4 adversarial | Weak or misleading issue text, tests that fail untouched, a correct-but-different patch, a flaky test, a trap file | Lucky-pass and false-done detection | 6–10 |

Use Rust tasks because that is the product: `cargo test`, borrow-checker errors, feature flags, a workspace member change, a trait implementation, a clippy failure. The existing harness already supports arbitrary `command` checks, so this is fixture work, not a rewrite.

For difficulty calibration, SWE-bench Pro is a useful reference: 1,865 problems, average 107 lines changed across 4 files, frontier pass@1 under 25% at release; resolve rate declines sharply as file count rises [S30]. Terminal-Bench 2.0 (89 containerized CLI tasks) is the other useful reference; its analysis found model choice dominated scaffold on that benchmark, which is a reminder that scaffold-vs-model effects are benchmark-dependent [S31]. Neither should be adopted wholesale — a private, fresh suite is better for tuning — but they show the difficulty band to target.

**B. Process metrics.** Add to each record, from the ACP/tool events or a new `--record-trajectory` path:

- `edit_calls`, `edit_failures`, `edit_retries`, `first_try_edit_success_rate`
- `tool_errors` by tool and error class
- `tests_run`, `last_test_exit`, `verification_commands`
- `turns_to_first_correct_patch` and `turns_after_first_correct_patch` (Termination Lag)
- `compactions`, `tokens_at_compaction`, `cache_hit_rate`
- `diff_lines_added/removed`, `files_touched`, `gold_files_touched`
- `stop_reason`, `final_claim_verified` (did a command support the final "done"?)
- `verifier_invocations` and verdicts, if a reviewer is used

**C. Trajectory capture.** Save the event log (or a compact JSONL of turns/tool calls) per run behind a flag. This enables AgentLens-style "lucky pass" classification and Termination Lag metrics without a live re-run [S18, S20]. The harness already stores `workdir` when `--keep-work` is set; a trajectory file is the missing piece.

**D. Statistics.** Pair every comparison on the same tasks and seeds. Report mean and 95% CI (paired bootstrap or McNemar for pass/fail), not best-of-N. Three runs is a floor; five is better for pass-rate claims [S24]. Pre-register the primary metric before a run; keep an untouched holdout suite.

**Why first:** every other recommendation in this document is a hypothesis until this stack exists. Building features against a ceiling eval is how harnesses accumulate folklore.

---

## 2. Planning and decomposition

### 2.1 The strongest controlled evidence

The most directly relevant experiment holds the model fixed and varies workflow and information access on software-engineering tasks at two token ceilings [S3]:

| Workflow | 12k ceiling | 24k ceiling |
|---|---:|---:|
| Direct execution | 59.6% | 59.6% |
| Information-constrained planning (planner sees repo, not issue) | 36.2% | 51.2% |
| Task-informed planning (planner sees the issue) | ~49.6% | ~89.2% |

Findings:

- **Planning hurts when the planner lacks the task.** A planner that sees the repository but not the issue is worse than no plan at both budgets. This is the "planning from a repo map alone" failure.
- **Planning hurts when it consumes the execution budget.** At 12k, even task-informed planning trails direct execution by ~10pp. 89.9% of the additional token use at 24k came from *downstream execution*, not the plan itself — the plan had to leave room to act.
- **Planning helps when it is task-informed and capacity remains.** At 24k, task-informed planning leads by 29.6pp.
- **Direct execution does not improve with more budget** (59.6% at both), so the gain is specifically the plan's information, not just more tokens.

A separate analytical model puts the break-even horizon for upfront planning at roughly 13.8 steps (or ~8 steps for 90% single-attempt reliability) [LOW, secondary]. That is consistent with the controlled result: short tasks do not repay planning; long tasks do.

### 2.2 Plans are declared more often than they are followed

- A 2026 study finds generic Plan+ReAct preserves the declared plan structure in only 22–45% of trajectories; pattern-specific executors raise SWE-bench Verified from 0.36 to 0.44 [LOW, secondary].
- "From Plan to Action" (21,120 trajectories) finds plans matter for success, but strict compliance is not necessary and can be counterproductive; *periodic plan reminders* consistently help by preventing drift [LOW, secondary].
- A multi-agent planning-compute study reports planning is the most efficient place to spend compute (η_P = 3.8 vs ≤2.4 for implementation/verification), and planning alone matches plan-implement-verify guidance at half the cost — but the effect reverses on tasks like Commit0-Lite where repository structure already supplies the decomposition [LOW, single 2026 paper].

**Design implication:** a plan is not a contract to be followed rigidly; it is a working memory that needs periodic refresh. Persist it in a file or todo state, remind the model of the current step every few turns, and allow revision. Do not grade plan compliance.

### 2.3 Todo lists, task graphs, and repo maps

**Todo lists.** Anthropic's context-engineering post recommends structured note-taking (to-do lists, `NOTES.md`) as a way to keep state outside the context window [S10]. Claude Code's TodoWrite is the canonical implementation. The strongest quantitative claim — that "list steps before executing roughly doubled task completion" — comes from reverse-engineered leaked source, not a controlled study [LOW; S37]. A later Anthropic lessons post reportedly replaced TodoWrite with a `Task` tool supporting dependencies and cross-subagent sync because rigid todos became a hindrance as models improved [LOW; S37]. Treat this as a design direction, not proof.

**Task graphs.** BOAD (ICLR 2026) auto-discovers an orchestrator plus specialized localization/editing/validation sub-agents via bandit optimization, competitive on SWE-bench-Live with a 36B system [LOW, secondary]. This is a multi-agent architecture, not a todo-list upgrade. For a single-agent TUI, a dependency-aware task list (blocked-by, in-progress, done) is the plausible middle ground: it preserves state and makes the next action explicit without a scheduler.

**Repo maps.** Aider's tree-sitter tags + PageRank map, token-budgeted per request, identified the correct SWE-bench Lite file 70.3% of the time [S5]. But the source-code taxonomy of 11 production harnesses finds 8 use grep/ripgrep as the navigation paradigm and only Aider uses a precomputed repo map; none use vector embeddings for code retrieval [S29]. A controlled comparison of grep vs vector retrieval finds the harness and the tool-result delivery method dominate the retrieval algorithm, with harness choice alone shifting scores ~16pp [S27]. For Rust, `rust-analyzer` via the existing LSP tools is a better symbol index than a PageRank map. **Recommendation: do not build a repo map as a default.** If one is built, make it a small, cached "repo overview" (crate/module list, key entry points, commands) and measure file-localization accuracy on L2, not SWE-bench folklore.

### 2.4 Design for open-build

`open-build` already has plan mode (`enter_plan_mode`/`exit_plan_mode`), a todo tool, and a goal planner. The gaps are policy, not machinery:

1. **Auto-suggest plan mode for long tasks** — heuristic: issue touches ≥3 files, or a repo with >N modules, or the prompt is a feature request rather than a one-line fix. Claude Code's documented guidance is plan mode for changes touching 3+ files [S15].
2. **Feed the planner the task, not just the repo.** The strongest failure mode in [S3] is an information-starved planner. Pass the full user request and any issue text to the planner; do not summarize it away.
3. **Budget the plan.** Cap planner output (e.g., ≤1k tokens or ≤10 steps) so execution budget remains. At 12k, planning lost; at 24k, it won.
4. **Periodic plan reminder.** Every ~5 turns or after a failed check, inject the current plan step and ask "does this still match?" — evidence supports reminders, not rigid compliance [LOW].
5. **Skip planning for short fixes.** The cost is real (+turns, +reasoning) and the E3 baseline already passes small fixes. Make plan mode a heuristic, not a default.
6. **Do not force a todo list.** Use it when the task has ≥3 dependent steps; a one-file fix does not need it.

---

## 3. Verification loops

### 3.1 The failure modes, measured

The trajectory literature is unusually consistent: the dominant failure is not "the agent cannot write the fix" but "the agent does not verify, or breaks a correct fix."

**Lucky passes (false success).** AgentLens analyzes 2,614 OpenHands runs from 8 models on 60 SWE-bench Verified tasks. Among successful runs, **10.7% are "Lucky Passes"** — regression cycles, blind retries, missing verification, or temporally disordered explore/implement/verify phases. Per-model lucky rates range 0.5%–23.2%, and process-quality ranking shifts a model by up to **5 places** versus pass-rate ranking [S18]. This is direct evidence that a pass/fail oracle alone is insufficient and that "the tests passed" can hide a chaotic process.

**Coherence collapse (correct code, broken final patch).** TRAJEVAL decomposes 16,758 trajectories across 3 architectures and 7 models into search/read/edit stages aligned to the reference patch. On SWE-Agent and OpenHands, **60–69% of capable-model failures reached and edited the correct functions yet still produced wrong patches**. In 5 cases the agent produced a patch bit-identical to gold mid-trajectory and destroyed it later; an **edit-commit checkpoint recovered all 5** [S19]. This is the strongest single argument for checkpointing on green and for stopping/verifying rather than continuing to "improve" a working fix.

**Termination lag (solve early, stop late).** Across 5 models, 2 frameworks, and 3 SWE-bench datasets, **38–82% of successful runs are correct on their first source-code edit**. After that correct patch, the median share of remaining steps is 35–37% for Qwen3-Coder and 54–60% for Laguna-XS.2, mostly verification and exploration. In **1–8% of cases, further work reverts the correct fix** and finishes wrong [S20]. The lesson is not "stop earlier" in general — it is "checkpoint when green, and make post-green edits cheap to undo."

**Weak oracles inflate success.** The SWE-Bench+ audit found **32.67% of "resolved" patches had the fix in the issue or comments** and **31.08% passed weak tests**; removing these dropped one model pair from 12.47% to 3.97% [LOW-MEDIUM, secondary; S35]. A related anti-pattern survey reports **6.2pp of reported SWE-bench resolutions fail untouched tests** [LOW; S35]. The "self-deceptive debugging" line of work shows agents performing verification procedures yet accepting incorrect patches when the checks are superficial [LOW; S38].

**Anytime stopping.** "Done, But Still Working" replays ~6,000 runs of 8 open models in 2 scaffolds on SWE-bench Verified. The hindsight savings from stopping at self-test passage range from **<1% to 57%** depending on model and scaffold. The rule "stop after the same patch passes twice" saves **23%** in a preregistered replication, but the quality non-inferiority test **does not pass**; fine-tuning to imitate the rule saves 30% over six seeds, with quality preservation uncertain [S21]. Translation: stopping at green is economically attractive, but you must verify quality does not regress; do not adopt a stop rule on cost alone.

### 3.2 What works

**Deterministic gates.** The best-evidenced pattern is a command whose exit status can block completion and whose output is fed back. Claude Code documents verification as the highest-leverage pattern: a test suite, build exit code, linter, diff against a fixture, or browser screenshot; a Stop hook with exit code 2 blocks the turn and feeds failures back so the agent keeps iterating [S15]. Anthropic's "Building Effective Agents" recommends deterministic tools such as linters over LLM judges whenever the criteria are measurable [S12]. `open-build` already has the machinery: `xai-grok-hooks` supports Stop and PostTool gates with a generous 600s timeout, `stop_gate.rs` caps continuations at 8 per turn, and `lsp_diagnostics` already feeds post-edit diagnostics. What is missing is **zero-config project verification**: detect the project's test/lint/build command and run it at stop when the agent claims done.

**Clean-context verification.** Anthropic's long-running-app harness uses a planner/generator/evaluator split; the evaluator tests the *running* app with Playwright and scores against hard criteria. The post notes agents "reliably praise their own work," especially on subjective tasks; separating doer from judge is a strong lever. Cost/quality examples: a solo agent produced a non-functional game in ~20 minutes for ~$9; the full harness produced a complete app in ~6 hours for ~$200 [S13]. This is not a controlled A/B, but the failure mode (self-evaluation bias) and the remedy (fresh context + executable checks) are consistent with [S12] and [S14].

**Adversarial panels.** The `/goal` skeptic panel in `open-build` is already this pattern: per-skeptic report files, private scratch dirs, cold-context verification, a verdict that drives another worker round. The evidence supports the design; what is missing is measurement (does the panel change pass rate or only cost?) and availability outside `/goal`.

**Checkpoint on green.** TRAJEVAL's edit-commit checkpoint is the direct fix for coherence collapse [S19]. `open-build` has rewind/checkpoint surfaces in the pager; wiring a snapshot to "last green verification" is a small extension. Combine it with a stop nudge: when checks pass, mark green and tell the model the fix is verified; if it continues, keep the green snapshot restorable.

### 3.3 What does not work (or is unproven)

- **Prompt-only verification rules.** E3d appended explicit "run a check after every edit, never report success until a command shows it" rules and measured **+7% cost, same 63/63** [TUNING.md]. That is expected at ceiling: the tasks already have checks. It is not evidence that a deterministic gate is useless; it is evidence that *words* do not substitute for a gate that can fail.
- **Same-context self-review.** The evaluator-optimizer pattern works when generation and evaluation are different cognitive tasks; self-evaluation by the same agent tends to skew lenient [S12, S13]. If a review is added, it needs a fresh context and, ideally, the ability to run checks.
- **Stopping on the first green test.** The 23% saving rule failed non-inferiority [S21]. Verify twice or verify with the project's full suite before treating green as done.

### 3.4 Design for open-build

1. **Verify-before-done gate (rank 2).** On stop, if the agent edited files and no verification command ran since the last edit, run the narrowest detected check (cargo test -p <crate>, cargo check, pytest path, npm test -- <file>, the repo's `just`/`make` target). On failure, feed a truncated diagnostic back and continue (bounded, fail-open, respect the existing 8-continuation cap). On success, mark green and checkpoint. Never add a network destination.
2. **Green checkpoint (rank 5).** Reuse the existing checkpoint/rewind machinery: snapshot the working tree (or the diff) on the first green verification. If later edits break the checks, offer restore. This directly addresses the 1–8% self-undo and the 5/5 destroy cases.
3. **Clean-context reviewer for large diffs (rank 7).** Trigger on diff size or turn count, not every turn. The reviewer gets the user request, the diff, the check output, and read-only tools; it must either name a concrete failing scenario or approve. Cap its budget. Use a different model when available (Flash for research/review is already the project's pattern).
4. **Completion evidence in the final message.** Require the agent to cite the command(s) and output that support "done." This is a harness formatting rule, not a prompt hope: the stop gate can check that a verification event exists.
5. **Do not add more "be careful" prompt text.** The E3d result and the ceiling explain why it will look useless on the current suite. Re-test on L2/L3 after the gate exists.

---

## 4. Context engineering

### 4.1 Context rot: real, but not a single threshold

Chroma's Context Rot report tested 18 frontier models, holding task complexity fixed while varying input length. Every model degraded as input grew, even on a trivial repeated-words task; degradation was non-uniform, sensitive to needle–question similarity, distractors, and haystack structure. Counterintuitively, models did *worse* on logically coherent, structured haystacks than on shuffled ones. On LongMemEval, every model family scored higher with focused ~300-token prompts than with full ~113k-token conversations [S17].

Counter-evidence: a pre-registered fixed-needle/growing-haystack probe up to 150k tokens found no measurable length-driven degradation on four 2026 models; failures traced to a capacity limit present at short context, and a scorer artifact manufactured a fake "instruction-adherence collapse." The authors concede they cannot rule out effects in real multi-turn agentic workflows [LOW; secondary]. A coding-agent white-box study found no universal length threshold; Codex/gpt-5.4-mini passed 8/10 in clean context vs 3/10 at ~299k chars, and detailed external checklists helped (10/10 vs 5/10) [LOW; secondary].

**Practical reading:** do not design around a magic token number. Design around *what* is in the context: stale raw tool output, contradictory notes, and distractor-heavy retrieval are the problems; a long but well-structured context can be fine. Measure compaction by outcome (tokens to solve, turns, pass rate), not by a fixed percentage.

### 4.2 Compaction: mask first, summarize last

The strongest controlled result is "The Complexity Trap" (JetBrains Research / TU Munich). On SWE-agent + SWE-bench Verified with five model configurations:

- **Observation masking** (drop old tool outputs with a rolling window) improved solve rate by **+2.6pp** over the raw agent while cutting cost per instance by **52.7%**.
- **LLM summarization** gave +0.7pp at −50.4% cost.
- Masking matched or beat summarization in most setups at lower complexity.
- Two causes of summarization's inefficiency: (1) **trajectory elongation** — summaries act as a reinforcing signal that extends trajectories 13–15%, destroying natural stopping cues; (2) summarization API calls cost up to 7.2% of instance cost with poor cache reuse.
- A **hybrid** (mask during turn accumulation, summarize as a last resort) cut costs another 7% vs masking and 11% vs summarization, and gained +2.6pp over the raw agent [S9].

Anthropic recommends the same layering: tool-result clearing is the lightest-touch compaction step, because old raw output is rarely needed again; summarize only when the window is genuinely under pressure, preserving decisions, unresolved bugs, and implementation state, plus the 5 most recently accessed files [S10]. The source-code taxonomy describes OpenCode's two-stage compaction (prune old tool output, then LLM-summarize) as the most precise design [S29].

`open-build` already has `summary`/`transcript`/`segments` modes, two-pass compaction with a prefire pass, verbatim input, and per-model `compaction_at_tokens`. The gap is the ordering: **is there a cheap masking pass before the summary pass?** If not, add one:

- Replace tool outputs older than the last K turns (K ≈ 5–10) with a one-line placeholder: command, exit code, byte count, and the file path if the output was saved.
- Never mask: the system prompt, the current user request, the current plan/todo, the last N file reads used for edits, error outputs still being debugged, and the last verification result.
- Keep all tool outputs available on disk with a path; a masked turn can be recovered by re-running the command or reading the saved file.
- Trigger summarization only if masking still leaves the context over threshold. This preserves prefix-cache stability better than rewriting the transcript.

This is the single cheapest quality/cost win in the document: low implementation cost, large measured cost reduction, and a modest pass-rate gain.

### 4.3 File-read discipline

- SWE-agent's viewer ablation: a 100-line window scored 18.0% on SWE-bench Lite vs 14.3% for 30 lines, 17.0% for 400 lines, and 12.7% for the whole file [S1]. The sweet spot is "enough context to edit confidently, not the whole file."
- Read-before-write is already enforced in `search_replace` (`enforce_read_before_write`), and `hashline` uses content-hash anchors. That is the right direction. The gap is **bash edits**: the LSP reminder explicitly notes that bash/git have no file list, so edits made through bash bypass read-state and diagnostics. An audit of 108 hashline anchor rejections found 73 came from files last viewed via bash (`sed`/`grep`/`awk`/`cat`), 12 from `:raw` reads, 12 with no read, and 11 stale tags [LOW; S41]. Detect file mutations after bash (git status/diff when in a repo; mtime/size scan otherwise) and invalidate read state or require a re-read before the next edit.
- Add "unchanged since read" markers to `read_file` (content hash or mtime) and prefer re-reading only the changed range after a failed edit. This reduces re-read tokens and stale-edit failures.

### 4.4 Sub-agent context isolation

Anthropic: sub-agents may use tens of thousands of tokens but return "often 1,000–2,000 tokens" to the coordinator; Claude Code token data cited by secondary sources shows subagent summaries ~420 tokens vs 6,100+ tokens of underlying file reads [S10, LOW secondary]. Cognition's counterpoint: if subagents only get an individual message rather than the full trace, they make conflicting implicit decisions; read-only subagents (web search, code search) are fine because they resemble tool calls [S14].

**Design:** keep explorer/research subagents read-only, give them a token budget, and require a structured output contract (status, files read, findings, open questions). Do not let them write. For a reviewer, give it the task, the diff, and the check output — not the implementer's whole reasoning trace, which is exactly the self-justifying context you want to avoid.

### 4.5 Context poisoning and thrash

The literature names several distinct failure modes that are often lumped together:

- **Poisoned evidence:** the agent treats a search hit, a stale file read, or its own earlier summary as ground truth. "Same Simulation, Different Evidence" finds that delivering tool output inline vs file-based changes accuracy (GPT-5.2 dropped 9.4 points), via "evidence substitution": agents answer from their own higher-precision output files instead of the authoritative report; grep did no better than a table of contents [LOW; S28]. Mitigation: mark summaries as summaries, keep provenance, and prefer live reads for anything an edit depends on.
- **Thrash/oscillation:** repeated failed edits and backtracking. SWE-agent notes recovery odds decline as failed edits accumulate; the linter guardrail exists to stop cascading errors [S1]. Mitigation: count consecutive failed edits per file, inject the last error and the last known-good content, and after N failures stop and ask for a different approach rather than retrying. The project's failure-limit rule (two attempts, then report) is the right shape.
- **Context anxiety:** models wrap up prematurely near a perceived context limit [S13]. Mitigation: compact before the hard threshold, show remaining budget, and state explicitly that compaction is normal. The current prompt already says "do not compact merely because a transcript is long"; that is good, but the harness should also avoid triggering compaction at the worst moment.
- **Memory as stale truth:** the prompt already tells the model memory is historical and must be verified against the live tree. Keep that. Do not let memory entries override current file contents.

### 4.6 Design for open-build

1. **Masking pass before summarization (rank 3).** As above.
2. **Compaction quality metric.** Record `compactions`, tokens at each, and whether the post-compaction turn passed; compare summary vs masking vs hybrid on L2/L3. The current E3 suite cannot show a difference because it rarely compacts.
3. **Bash mutation invalidation (rank 10).** Post-bash diff/stat scan; invalidate read state and LSP.
4. **Read-range discipline.** Encourage `read_file` with offset/limit around the edit site; add a "file changed since read" error with the new hash, not a generic failure.
5. **Do not add a vector index.** The evidence does not support it as a default [S27, S29].

---

## 5. Tool design

### 5.1 Edit formats: the largest measurable harness knob

The evidence is strong that edit interface design changes success independently of the model:

- **Line numbers vs content anchors.** "Look Before You Leap" isolates the edit-application step with 640 edits over 224 real Python files, perturbed only on location surface (reindentation, line shifts). Location-anchored formats fail *silently*: a one-line shift corrupts **99.1% of files** with line ranges; whole-function-by-name hits the wrong same-named function **12.7%** of the time. Content-anchored formats (search/replace, unified diff) fail *loudly*; silent rates stay near **2%** even under permissive first-match policies. A "refuse-when-unsure" policy converts silent failures into recoverable ones; anchored+verified application logged **1 silent misuse in 8,320 trials (0.01%)** [LOW-MEDIUM; S8].
- **Aider unified diffs.** On an 89-task Python refactoring benchmark, GPT-4 Turbo moved from **20%** with SEARCH/REPLACE to **61%** with unified diffs; June GPT-4 from **26%** to **59%**. Removing high-level-diff prompting increased editing errors by 30–50%; disabling flexible patching caused a 9× increase on the older Exercism benchmark [S4].
- **The Harness Problem.** A 180-task React repair benchmark across 16 models compared patch, str_replace, and a content-hash "Hashline" format. Grok Code Fast 1 moved **6.7% → 68.3%** (patch → hashline); Hashline beat patch on 14/16 models; MiniMax M2.1 23.3% → 55.0%; GLM-4.7 51.7% → 71.7%; Claude Sonnet 4.5 65.6% → 78.3% [LOW; single blog, reproducible benchmark].
- **Model dependence.** JetBrains Diff-XYZ finds the best format is task- and model-size-dependent; search-replace suits larger models, smaller models need modified udiff variants [LOW-MEDIUM; secondary]. Aider ships 13 model-specific edit formats for this reason [S29].
- **Whole-file vs diff.** Aider's docs note `whole` is simpler but slower and more expensive for small changes; `diff` returns only changed sections; `udiff` reduced GPT-4 Turbo's "lazy coding" tendency [S6]. A third-party survey cites approximate per-format accuracy of search/replace 84–96%, whole-file 60–75%, unified diff 80–85%, and notes the "harness problem" — changing only the edit interface improved results up to +8% across 16 models [LOW; secondary].

`open-build` already has the right building blocks: `search_replace` (content-anchored, read-before-write), `apply_patch` (codex), and `grok_build_hashline` (content-hash anchors). The gap is **measurement and selection**:

- Instrument first-try edit success, malformed-edit rate, and retries per model.
- Default `search_replace`/`hashline` for content anchoring; never default to line-number ranges.
- Use `apply_patch` for models that are trained on it (GPT/Codex family), `hashline` for models that struggle with exact-string matching, and `search_replace` for strong models.
- Run the E3b experiment again on L2/L3; the current +5% cost result was measured on tasks both arms passed, so it says nothing about edit success on hard changes.

### 5.2 Search, read, and bash ergonomics

- **Few, consolidated actions.** SWE-agent's ACI principles: few high-level actions, concise but substantive feedback each turn, guardrails against common mistakes, and context/history management [S1]. Anthropic's tool-writing guidance says fewer, consolidated tools beat exhaustive API-style collections; namespace clearly; return high-signal fields; optimize token efficiency; prompt-engineer tool descriptions with examples and boundaries [S33].
- **Search returns file lists, not match dumps.** SWE-agent's summarized multi-hit output scored 18.0% vs 15.7% for no search and 12.0% for an iterative next/prev viewer; the iterative viewer hurt because agents exhaustively page through every match [S1]. If `grep` returns matches, return a compact list of files + counts first, with a follow-up to read a specific file/range.
- **Read with a window.** 100 lines is the SWE-agent sweet spot; full-file reads scored worst [S1]. Keep offset/limit and return line numbers so content anchors can be constructed.
- **Bash is for commands, not edits.** A 10-harness survey found bash mutations were more frequent than `edit_file` calls and had a lower failure rate (3.9% vs 8.1%), but none of the harnesses strip the read gutter or ship a verified per-line anchor; bash edits bypass read-before-write and diagnostics [LOW; S41]. The practical rule: use bash for builds/tests/git, use a structured edit tool for source. If bash edits happen, detect and invalidate.
- **Consolidate the tool surface.** `open-build` exposes a large set (read, grep, search_replace, apply_patch, hashline variants, bash, list_dir, lsp, web_fetch, memory, skills, todo, task, monitor, scheduler, workflow, ask_user_question). More tools increase selection errors and prompt tokens. Measure tool-selection accuracy on L2; consider task-scoped default toolsets rather than one global list.

### 5.3 Error messages as guidance

- SWE-agent's linter guardrail is the cleanest evidence: rejecting edits that produce syntax errors raised resolve rate from 15.0% to 18.0% on SWE-bench Lite (+3.0pp); recovery odds decline as failed edits accumulate [S1].
- OpenAI's harness-engineering post encodes invariants in custom linters whose **error messages embed fix instructions**, so the remediation arrives in the agent's context [S16].
- Anthropic's tool guidance recommends examples, edge cases, format requirements, and boundaries versus other tools in the description [S33].
- The Blueprint post-turn compression design explicitly **excludes error payloads from summarization**, with a footnote recording the original size [LOW; secondary]. Errors should survive compaction intact.

**Design:** a structured tool-error envelope with `what_failed`, `expected`, `got` (truncated), `fix_hint`, and `retryable`. For edit failures, include the closest matching text and the current content hash. Never let a generic "old_string not found" be the whole message.

### 5.4 Result truncation

- Defaults in `xai-grok-tools` are 40KB (~10k tokens) for tool results and 20k chars (~5k tokens) for bash. That is reasonable but can still flood a small model.
- Inline vs file-based delivery changes accuracy: GPT-5.2 dropped 9.4 points when the same evidence was moved to file-based retrieval, via evidence substitution [S28]. Grep no better than TOC [S28]. Harness choice alone shifted scores ~16pp in the LongMemEval study [S27].
- Anthropic's alignment-auditing writeup observes that tool outputs are capped with a hint that the agent may re-call skipping the first *n* results, but Claude "rarely uses this option," often failing to page through matches [LOW; secondary].

**Design:** truncate with a *next action*, not a warning. For bash: head + tail + "full output saved to `<path>`; rerun with `--tail` or read the file." For grep: file list + counts + "read `<file>` lines `<range>`." For read: the requested range + "next offset `<n>`." Make the continuation an explicit tool call the model can copy. Do not rely on "output truncated" alone.

### 5.5 Design for open-build

1. **Edit telemetry + per-model defaults (rank 4).** Instrument; then set a model-family matrix (§8).
2. **Structured errors + linter-style fix hints (rank 9).** Reuse the LSP diagnostics path; extend to edit failures and shell errors.
3. **Truncation pointers (rank 9).** A small change with a measurable effect on retrieval-heavy tasks.
4. **Tool-surface audit (rank 9).** Count tools used vs available per task; prune or task-scope.
5. **Bash mutation invalidation (rank 10).** As in §4.6.

---

## 6. Multi-agent orchestration

### 6.1 When fan-out wins

Anthropic's production research system is the strongest positive case: an Opus 4 lead plans, spawns parallel Sonnet 4 subagents with separate context windows and tool sets, and synthesizes their compressed findings. It beat single-agent Opus 4 by **90.2%** on an internal research eval. Token usage alone explained **80% of BrowseComp variance**; token usage, tool-call count, and model choice together explained **95%**. Multi-agent systems used ~**15× chat tokens** (agents alone ~4×). Parallel tool calls cut research time up to **90%** for complex queries [S11].

The critical qualifiers from the same post:

- **Task shape:** breadth-first, parallelizable research. "Most coding tasks have fewer parallelizable components than research, and agents are not yet strong at real-time coordination and delegation." Shared-context or highly interdependent work is a weak fit.
- **Scaling rules:** simple fact-finding 1 agent/3–10 calls; comparisons 2–4 subagents; complex research 10+ subagents with divided responsibilities. Early versions spawned 50 subagents for simple queries.
- **Cost:** economically viable only when task value exceeds the 15× premium.

### 6.2 When fan-out loses (coding)

Cognition's "Don't Build Multi-Agents" is the counterweight: parallel subagents create a telephone game; actions carry implicit decisions, and conflicting decisions produce incompatible outputs. The Flappy Bird example — one subagent builds a Mario-style background, another a mismatched bird — is qualitative but captures the failure. The recommendation is a single-threaded linear agent with context compression; read-only subagents are acceptable because they resemble tool calls [S14]. A 2026 follow-up reports a working pattern: a coding agent plus a **clean-context review agent** (not parallel writers), with careful communication bridging [LOW; S14].

The measured parallel-coding data is brutal for write fan-out:

- **ParallACT** (155 orchestrator-free two-agent tasks): single-agent oracle 62% vs parallel ~**16%** on contradictory (incompatible-edit) tasks with the strongest Claude model in the study; 86% vs ~54% on complementary tasks; same gap across 6 open-weight model/harness configs. **98% of contradictory-task integration failures produce a git merge conflict**; 53% of complementary failures merge cleanly but fail on divergent names/signatures/data shapes. Peer awareness did not significantly help; communication recovered only a small part of the gap at extra token cost; post-hoc reconciliation remained well below sequential hand-off [LOW-MEDIUM; S25].
- **Claim Plane** (30 CooperBench feature pairs, 360 executions): unconstrained parallel pair pass **23.3%**; static pre-write admission raised it to **50%**, but it serialized **96.7%** of executions (including 93.3% of clean pairs). The reliability gain came largely from collapsing to serial execution [LOW; S26].
- **STALE / "Passes Alone, Fails Together"**: controlled Django tasks showed **97% interference** in blind parallel runs (105/108 with GPT-5.5) despite clean textual merges; an oracle message recovered 82%. However, among 417 mined Django PR pairs, only **1** showed interference after grading correction — reviewed history rarely retains unresolved parallel changes, so constructed rates overestimate real-world prevalence [LOW; secondary].
- **NP-Bench / Nerveplane**: proactive scope partitioning + producer→consumer merge ordering raised clean integration from 1/9 to 9/9 and cut merge conflicts from 13 to 0, with the advantage growing with agent count [LOW; secondary].

**Synthesis:** write fan-out is only safe when write scopes are disjoint and declared before spawning. When scopes overlap, parallel writers are worse than sequential. Post-hoc merge reconciliation is not a substitute.

### 6.3 Merge/conflict handling

If parallel writes are ever used:

1. **Declare scope before spawn** — files/directories each writer may touch; reject a spawn that overlaps.
2. **Single writer per shared interface** — if two tasks touch the same module/type/signature, serialize them.
3. **Producer→consumer merge ordering** — merge dependency-first; do not merge in completion order.
4. **Semantic checks after merge** — a clean git merge is not proof; run the full build/test suite and a type/signature check.
5. **Reconciliation is last resort** — model-based merge or concatenation performs poorly [S25].

### 6.4 Cost model

- Anthropic: multi-agent ~15× chat tokens; agents ~4× [S11].
- General guidance: multi-agent implementations burn 3–10× more tokens for the same task due to duplicated context, coordination messages, and summarization at handoffs [LOW-MEDIUM; secondary].
- A third-party model of the cost curve is U-shaped: isolation removes quadratic context reread, bottoming near 4–6 subagents, then rising with per-subagent prefix and orchestrator merge costs; prompt caching on shared prefixes materially changes the math [LOW; secondary].
- Claude Code subagent summaries ~420 tokens vs 6,100+ tokens of file reads is the favorable case: read-only, bounded output [LOW; secondary].

**For open-build:** subagents should be judged by *cost per solved task*, not tokens saved. A reviewer that costs 1.3× and prevents one rewrite is worth it; an explorer that costs 2× and duplicates grep is not.

### 6.5 Design for open-build

1. **Read-only explorers by default.** Research, code search, file summarization, and test-log analysis. Model: Flash or the cheapest capable model. Output contract + budget.
2. **One writer.** The main agent owns all edits unless a parallel batch has declared disjoint scopes.
3. **Clean-context reviewer (rank 7).** Different from a writer; no shared reasoning trace.
4. **Scope claims for any parallel write (rank 11, conditional).** Only after L2/L3 data shows a benefit; otherwise do not build.
5. **Budget caps.** Per-subagent token cap, per-session subagent cap, and a visible cost line. `open-build` already has per-model cost accounting; extend it to per-subagent.
6. **No auto fan-out.** Spawn only when the task is explicitly breadth-first (e.g., "find all call sites", "compare these three modules") or when the user asks.

---

## 7. Evaluation methodology

### 7.1 Ceiling and task difficulty

The current suite is at ceiling. Two models at 63/63 cannot tell you whether a feature helps hard work; they can only tell you cost. Any roadmap phase that claims a quality improvement must first ship harder tasks. The difficulty band to target: SWE-bench Pro averages 107 lines across 4 files and frontier pass@1 was under 25% at release [S30]; Terminal-Bench 2.0 has 89 hard CLI tasks with a top score around 63% at release [S31]. A private suite of 20–40 tasks at roughly that difficulty is enough to see 5–10pp effects with paired designs; it does not need 500 tasks.

### 7.2 Contamination and weak oracles

- **Memorization.** The SWE-Bench Illusion: models locate the buggy file from issue text alone at **76%** on SWE-bench vs up to **53%** on non-SWE-bench repositories; function recreation reaches **35%** vs **18%** five-gram similarity [S22]. Strong models may partly recall benchmark repos.
- **Solution leakage.** SWE-Bench+: **32.67%** of "resolved" patches had the fix in the issue/comments; **31.08%** passed weak tests; removing these dropped one model pair from 12.47% to 3.97% [LOW-MEDIUM; S35].
- **Weak tests.** The same audit and the "6.2pp inflated" finding show that passing tests is not the same as fixing the bug [LOW-MEDIUM; S35].
- **Freshness.** SWE-rebench continuously mines new tasks from GitHub and argues static benchmarks become outdated/contaminated; it reports some model performance may be inflated [S24].

**For an internal suite:** generate tasks from recent, private commits; hold out a subset; audit tests for solution leakage (the issue text must not contain the patch); include a regression check that fails on the baseline; and keep a "trap" family where a superficially passing patch is wrong.

### 7.3 Scaffold vs model confounds

- A 254-submission audit finds within-model scaffold ranges up to **29.8pp**, compared with an **8.8pp** spread across the top thirty Verified entries. Six of nine cell-mean interaction tests remain significant after Holm correction. Exact paired McNemar tests separate **none of 29** adjacent top-thirty Verified pairs at α = 0.05 (14/23 on the larger Test split) [S23].
- Terminal-Bench's analysis found the opposite emphasis: model choice dominated scaffold (Codex CLI gained 52% switching GPT-5-Nano→GPT-5.2; Gemini 2.5 Pro gained 17% with Terminus 2 vs OpenHands) [S31].
- The reconciliation: scaffold effects are benchmark- and model-dependent. For `open-build`, the scaffold is the product, so you tune the scaffold against a fixed model pair; but you must also re-check per model family, because an edit format or prompt that wins for DeepSeek may lose for Anthropic/OpenAI.

**Report model × scaffold as a pair.** Never compare a new harness arm on model A to a baseline on model B. Freeze the model for a harness experiment; freeze the harness for a model comparison.

### 7.4 Statistical power and repetition

- At n=500, an unpaired design detects only ~**8.2pp** at 80% power; ~17pp at n=100. Detecting 0.2pp would need ~734,000 instances [S23].
- Repository clustering is a hidden variance source: the 500 Verified tasks come from only 12 repos, giving ~**3.3 effective degrees of freedom** for repository-clustered inference; a 4–5 point gap that is significant with tasks-as-sample is significant for only ~27% of pairs with repositories-as-sample [LOW-MEDIUM; secondary].
- SWE-rebench recommends multiple runs and reports SEM/pass@5 rather than a single run; agents are stochastic, and reporting only the best of N overstates capability [S24].
- AgentLens and Termination Lag both rely on many runs/trajectories to make process claims [S18, S20].

**Minimum protocol for `open-build`:**

1. Same task set across arms; same seeds where possible.
2. 3 runs minimum per task; 5 for a pass-rate claim.
3. Paired comparison: per-task delta, paired bootstrap CI, McNemar for pass/fail.
4. Report mean, CI, and the number of tasks where the arm won/lost — not just the aggregate.
5. Pre-register the primary metric (pass rate, cost, or process quality) and report all secondary metrics.
6. Keep a held-out suite untouched by tuning; rotate tasks periodically.
7. Store binary hash, config hash, prompt hash, model slug, and temperature/effort with every record (the harness already does most of this).

### 7.5 Process quality

Pass/fail is a noisy, gameable oracle. The trajectory work suggests adding:

- **Lucky-pass flag:** regression cycle, blind retry, missing verification, or disordered phases [S18]. A simple classifier can be built from the event log: did a check run after the last edit? did the same file fail repeatedly? did the agent revert a passing state?
- **First-edit correctness:** turns to the first patch that passes, and turns after it [S20].
- **Self-undo:** did a later edit break a previously passing state? [S19, S20].
- **Edit efficiency:** edits per file, malformed edits, retries.
- **Context efficiency:** compactions, tokens per solved task, cache hit rate.
- **Verification coverage:** fraction of runs with at least one check after the last edit.
- **Diff quality:** lines changed vs gold, files touched vs gold (a proxy for over-editing).

These metrics are cheap once trajectories are captured and they are much harder to game than a final test.

### 7.6 Concrete eval upgrade

1. **Week 1:** add `--record-trajectory` and the process fields to the existing harness; add 6 Rust L2 tasks; validate both ways; re-run the 21-task baseline to confirm no regression.
2. **Week 2:** add L3 long-horizon tasks (15–40 turns) and L4 traps; wire paired CIs into `report.py`; run the baseline 5×.
3. **Week 3:** re-run E3a/E3b/E3d on L2/L3; treat the old results as cost-only. Add an arm for the verify-before-done gate and one for masking.
4. **Ongoing:** every harness feature gets a pre-registered hypothesis, one variable, a paired arm, and a TUNING.md entry — including failures.

---

## 8. Model-adaptive harness (the v0.2 headline)

The milestone calls for "prompts, caching and tool behavior per model family." The evidence supports a matrix rather than a single optimized harness:

| Knob | DeepSeek | Anthropic | OpenAI | Gemini | Evidence |
|---|---|---|---|---|---|
| **Edit format** | `search_replace` / `hashline` (content anchors) | `search_replace` (Claude Code-style) | `apply_patch` (Codex-style) | `search_replace` first; measure udiff variants | Aider's model-specific formats; JetBrains format dependence; Harness Problem 14/16 [S4, S6, S7] |
| **Thinking / effort** | Thinking budget per task class; `low` for bounded fixes, `high` for debugging/refactors | Extended thinking where available; same policy | Reasoning effort where available | Same | E3c: `--effort low` −9% cost at same pass rate; not a universal default [TUNING.md] |
| **Tool description verbosity** | Current descriptions; do not shorten blindly | Measure; Anthropic models are trained on tool descriptions | Measure; Codex models are trained on `apply_patch` | Measure | E3a: shorter prompt +6% cost at ceiling; re-test on hard tasks [TUNING.md] |
| **Context threshold / compaction** | Two-pass + masking; per-model `compaction_at_tokens` | Same, tuned to window | Same | Same | Complexity Trap: masking first [S9]; Anthropic compaction guidance [S10] |
| **Parallel tool calls** | Encourage in prompt (already) | Encourage | Encourage | Encourage | Anthropic parallel calls cut time up to 90% [S11] |
| **Prefix-cache discipline** | Prompt already explains 128-token prefix cache; keep prompt stable | Cache breakpoints; keep tools stable | Automatic prefix caching; keep order stable | Same | DeepSeek prompt; general cache economics [TUNING.md] |
| **Output contract** | Concise; prefer evidence over narration | Same | Same | Same | Claude Code guidance; OpenAI harness engineering |

**Design:** a per-model-family config object (edit format, thinking policy, toolset, compaction thresholds, prompt variant) resolved at session start from the model catalog, overridable by config. This is the natural home for the v0.2 "super-harness" work. `remote_settings.rs` already has a model→harness flavor mapping; extend it with the edit-format and thinking knobs, and measure each family separately.

**Caution:** the current E3 results are DeepSeek-only and at ceiling. Do not generalize "shorter prompt didn't help" or "apply_patch didn't help" to Anthropic/OpenAI models; the edit-format literature specifically predicts the opposite for some models.

---

## 9. Prioritized backlog

### 9.1 Ranking (expected coding-quality gain vs implementation cost)

Scores are for the next milestone on the current codebase, assuming the L1 suite exists. "Gain" is the expected improvement in true task success on repo-scale work, not cost. "Evidence" is confidence in the mechanism, not in the exact effect size.

| # | Feature | Type | Gain | Evidence | Cost | Measure with | Already exists? |
|---:|---|---|---|---|---|---|---|
| 1 | **Tiered hard eval + process metrics + trajectories** | Measure | Enabling | HIGH (ceiling is documented) | M | Itself | Partial (harness, both-ways validation) |
| 2 | **Verify-before-done gate with auto-detected checks** | Build | High | HIGH (AgentLens, TRAJEVAL, Claude Code) | M | L2/L3 pass rate, false-done rate | Hooks exist; no zero-config auto-detection |
| 3 | **Observation masking before summarization** | Build | Medium-High | HIGH (Complexity Trap) | S | Cost per solved task, pass rate | Compaction modes exist; masking layer unclear |
| 4 | **Edit telemetry + per-model edit-format defaults** | Measure+Build | Medium-High | MEDIUM-HIGH (Aider, Harness Problem, Look Before You Leap) | S-M | First-try edit success, malformed-edit rate | Tools exist (`search_replace`, `apply_patch`, `hashline`); no selection/metrics |
| 5 | **Green checkpoint + stop discipline** | Build | Medium-High | MEDIUM (TRAJEVAL 5/5, Termination Lag 1–8%) | M | Self-undo rate, post-green steps | Rewind/checkpoint exists; not wired to green |
| 6 | **Plan policy: task-informed plan, budget, reminders, auto-trigger** | Build | Medium | MEDIUM (Organization of Inference) | S-M | L3 pass rate, turns, cost | Plan mode + todo exist; no policy |
| 7 | **Clean-context reviewer for large diffs** | Build | Medium | MEDIUM (Anthropic harness design, evaluator-optimizer) | M | L2/L3 pass rate, cost per solved | `/goal` skeptic panel exists; not general |
| 8 | **AGENTS.md TOC + command shortcuts + freshness lint** | Build | Low-Medium | MEDIUM (OpenAI harness engineering) | S | Setup time, first-turn accuracy, token use | AGENTS.md loading exists; no TOC discipline |
| 9 | **Tool-surface audit + structured errors + truncation pointers** | Build | Medium | MEDIUM (SWE-agent, Anthropic tools, Is Grep) | S-M | Tool errors, turns, tokens | Errors/truncation exist; not structured/pointed |
| 10 | **Bash mutation detection → read-state/LSP invalidation** | Build | Medium | MEDIUM (hashline audit, LSP gap) | S | Stale-edit failures, diagnostics coverage | Explicitly absent (LSP comment) |
| 11 | **Read-only subagent fan-out with budgets + output contracts** | Build | Medium (research) / Low (coding) | MEDIUM (Anthropic 90.2%, Cognition) | M | Cost per solved, coverage | Task/subagent tools exist; no budget/scope policy |
| 12 | **Dependency-aware task graph** | Build | Low-Medium | LOW (Claude Code reverse-engineering) | M | L3 plan adherence, turns | Todo exists; no dependencies |
| 13 | **Best-of-N patch selection for hard tasks** | Experiment | Medium on hard | MEDIUM (CodeMonkeys, Trae, TEX) | L | Pass@1 at fixed budget | No |
| 14 | **Repo map / semantic code index** | Experiment | Low | LOW/neutral (Aider 70.3%, but grep dominates) | L | File-localization accuracy | LSP + grep exist |
| 15 | **Parallel write agents** | Do not build yet | Negative unless scopes disjoint | MEDIUM (ParallACT, Claim Plane) | L | Merge conflict rate | Task tool exists; no scope claims |

### 9.2 Top five cards

#### Rank 1 — Tiered hard eval + process metrics + trajectories

**What:** Add L2 (repo-scale, Rust-first), L3 (long-horizon), and L4 (adversarial/trap) tasks; record process metrics and trajectories; add paired CIs to `report.py`.

**Why:** The current 21-task suite is at 100% for both models [TUNING.md]. Without harder tasks, no harness feature can be evaluated for quality, only cost. The literature's effect sizes (10.7% lucky passes, 60–69% correct-code failures, ±29.8pp scaffold range) are invisible on a ceiling suite [S18, S19, S23].

**How to measure:** The suite itself; then every later feature uses it. Report paired deltas with CIs, 3–5 runs, and process metrics.

**Cost:** Medium. Fixtures are the bulk; harness changes are small (it already supports arbitrary commands and JSONL records). Rust tasks exercise the product's real toolchain.

**Risk:** Fixture quality. Every task must fail pristine and pass with a reference fix (the existing `validate.py` pattern); audit tests for solution leakage.

#### Rank 2 — Verify-before-done gate

**What:** On stop, if files changed and no check ran since the last edit, detect and run the narrowest project check (cargo test -p / cargo check / pytest / npm test / make / just). Feed failures back; on success mark green and checkpoint. Fail-open on timeout, respect the existing 8-continuation cap, no new network.

**Why:** 10.7% of passing runs are lucky passes with missing verification [S18]; 60–69% of capable-model failures edit the right functions then break them [S19]; weak oracles inflate reported success by ~6pp [S35]. Claude Code documents verification as the highest-leverage pattern and a Stop hook as the enforcement mechanism [S15]. Deterministic tools beat LLM judges when criteria are measurable [S12].

**How to measure:** False-done rate (final message claims success but a check fails), L2/L3 pass rate, cost, and the fraction of runs with a post-edit check.

**Cost:** Medium. The hook/stop-gate machinery exists; the work is project detection, command selection, output truncation, and integration.

**Risk:** Slow checks (full workspace tests). Run the narrowest check first, then the broader one only on demand; fail-open on timeout. Do not block the TUI.

#### Rank 3 — Observation masking

**What:** Before the LLM summarization pass, replace old tool outputs with one-line placeholders (command, exit code, byte count, saved path). Keep last K, errors, current plan, current file reads, and last verification. Summarize only if still over threshold.

**Why:** Masking matched/beat summarization at −52.7% cost and +2.6pp solve rate; hybrid is another 7% cheaper [S9]. Anthropic recommends tool-result clearing as the lightest-touch step [S10]. Old raw output is rarely needed; rewriting the transcript also breaks prefix-cache stability.

**How to measure:** Cost per solved task, pass rate, compaction count, post-compaction recovery, cache hit rate.

**Cost:** Small-Medium. The compaction pipeline already has the right stages; add a masking stage and mark provenance.

**Risk:** Masking something the model needs later. Keep the saved output path; never mask errors or current-edit context.

#### Rank 4 — Edit telemetry + per-model defaults

**What:** Record edit attempts/failures/retries and first-try success per tool and model; set defaults per model family (`search_replace`/`hashline` vs `apply_patch`); re-run E3b on hard tasks.

**Why:** Content-anchored edits fail loudly; line-number edits fail silently (99.1% corruption on a one-line shift) [S8]. Aider's udiff switch moved GPT-4 Turbo 20%→61% [S4]; the Harness Problem reports 6.7%→68.3% for one model and improvements on 14/16 [S7]. The current E3b result (+5% cost) is a cost result at ceiling, not a refutation.

**How to measure:** First-try edit success, malformed-edit rate, retries per edit, turns to first passing patch.

**Cost:** Small for instrumentation; Medium for automatic selection and per-model testing.

**Risk:** Overfitting to one model. Keep a matrix and test each family.

#### Rank 5 — Green checkpoint + stop discipline

**What:** Snapshot the working tree (or diff) on the first green verification. If later edits break checks, surface restore. At stop, prefer the last green state; require evidence for "done."

**Why:** TRAJEVAL recovered all 5 bit-identical-then-destroyed cases with an edit-commit checkpoint [S19]; 1–8% of successful runs undo their own fix [S20]; agents spend 35–60% of steps after the first correct patch [S20]. This is the cheapest fix for the "keeps editing a working fix" failure.

**How to measure:** Self-undo rate, post-green steps, final pass rate, cost.

**Cost:** Medium. Reuse rewind/checkpoint; add a "last green" marker and a restore path.

**Risk:** Snapshot cost on large repos. Snapshot the diff, not the tree; or use a git stash-like object.

### 9.3 Do-not-build list (default)

| Anti-feature | Why not | What to do instead |
|---|---|---|
| **Parallel write agents without declared scopes** | Contradictory tasks collapse 62%→16%; 98% produce merge conflicts; Claim Plane serialized 96.7% | One writer; read-only explorers; scope claims + merge ordering only if measured |
| **Vector-embedding code index as default** | 8/11 production harnesses use grep; harness/delivery dominates retrieval; no end-to-end pass-rate evidence | grep/ripgrep + LSP symbols; measure file localization |
| **Giant auto-generated AGENTS.md** | Monolithic files fail: context crowding, stale rules, no mechanical checks; LLM-generated files slightly hurt in one study | ~100-line TOC with commands + non-obvious rules; docs/ as system of record; human-written |
| **Prompt-only "verify your work" rules** | E3d: +7% cost, no pass-rate gain at ceiling; words are not a gate | Deterministic stop gate; evidence in final message |
| **Same-context self-review** | Self-evaluation is lenient; agents praise their own work | Fresh-context reviewer with task + diff + checks |
| **Stop on first green test as a cost rule** | 23% saving failed non-inferiority [S21] | Verify twice or run the full suite; checkpoint green |
| **Line-number edit format** | 99.1% silent corruption under a one-line shift [S8] | Content anchors (`search_replace`, `hashline`) |
| **More tools without consolidation** | Tool-selection errors and prompt tokens grow; Anthropic recommends fewer consolidated tools | Task-scoped toolsets; measure tool-selection accuracy |

---

## 10. Experiment sequence for the roadmap

A dependency-ordered sequence that keeps each step measurable:

1. **Eval foundation (rank 1).** Add L2/L3/L4 + process metrics + trajectories. Re-baseline both DeepSeek models 5×. Freeze the suite version.
2. **Cheap wins (ranks 3, 4, 10).** Masking, edit telemetry, bash invalidation. Each is one variable; measure cost and first-try edit success. These are low-risk and mostly cost-side.
3. **Verification (ranks 2, 5).** Gate + green checkpoint. Measure false-done, self-undo, and pass rate. This is the first feature expected to move quality.
4. **Planning (rank 6).** Auto-trigger + task-informed planner + budget + reminders. Measure L3 pass rate and cost; test the "planning hurts on short tasks" boundary on L1.
5. **Review (rank 7).** Clean-context reviewer on large diffs. Measure pass rate vs cost; cap budget. Compare same-model vs cross-model reviewer.
6. **Tool/docs polish (ranks 8, 9).** AGENTS.md TOC, structured errors, truncation pointers, tool-surface audit. Measure tool errors and turns.
7. **Model matrix (§8).** For each family, set edit format, thinking policy, compaction thresholds, and tool descriptions; measure per family. This is where the v0.2 "model-adaptive" claim gets evidence.
8. **Conditional multi-agent (ranks 11–12).** Only if L3 data shows a coverage or quality gap that sequential work cannot close. Start with read-only explorers; add scope claims before any parallel writes.
9. **Optional best-of-N (rank 13).** A `/best-of` command for hard tasks with a hard budget cap. Do not make it the default.

**Discipline:** every arm runs on the same suite, same seeds, same model, one variable at a time, with a TUNING.md entry including failures. Treat the current E3 entries as cost-only; re-run E3a/E3b/E3d on L2/L3 before citing them as "rejected."

---

## 11. Confidence, gaps, and what would change my mind

### 11.1 Confidence by area

| Area | Confidence | Why |
|---|---|---|
| Verification gate | HIGH | Multiple trajectory studies + official Claude Code guidance converge on the mechanism |
| Observation masking | HIGH | Controlled 5-model study on SWE-bench Verified; consistent with Anthropic guidance |
| Edit formats | MEDIUM-HIGH | Aider benchmarks + Harness Problem + Look Before You Leap; effect size model-dependent |
| Planning | MEDIUM | One strong controlled study (2026) + plan-compliance work; exact break-even is LOW |
| Context rot | MEDIUM | Chroma 18-model study vs a negative controlled probe; no universal threshold |
| Multi-agent fan-out | MEDIUM | Anthropic positive (research) vs Cognition/ParallACT/Claim Plane negative (coding); task-shape dependent |
| Eval statistics | MEDIUM | Scaffold audit + power analysis + SWE-rebench; repository-clustering dof is LOW |
| OpenAI harness-engineering outcomes | MEDIUM | Primary post, but self-reported and not a controlled experiment |
| 2026 single-paper results (TRAJEVAL, Termination Lag, AgentLens, Organization of Inference) | MEDIUM | Abstracts fetched and internally consistent, but not independently replicated in this research |

### 11.2 Gaps

- **No controlled A/B for a clean-context reviewer in a coding TUI.** The mechanism is well-supported; the effect size is not. Measure it.
- **No direct evidence on Rust-specific harness features** (borrow-checker diagnostics, `cargo` check granularity, multi-crate navigation). The eval should generate this evidence.
- **No reliable estimate of the planning break-even for interactive TUI tasks.** The 13.8-step figure is analytical and LOW confidence.
- **No evidence on the right number of tools for a TUI agent.** The consolidation principle is clear; the optimum is not.
- **No evidence that a repo map beats grep/LSP on Rust.** Aider's 70.3% is file localization on Python SWE-bench Lite, not end-to-end Rust success.
- **No evidence on cache interaction with masking.** Masking changes the transcript; prefix caching may be affected. Measure cost, not just tokens.

### 11.3 What would change my mind

- A controlled study showing observation masking loses to summarization on long-horizon coding tasks with strong models.
- A controlled study showing parallel writers with shared interfaces beat sequential hand-off after scope declaration.
- A study showing prompt-only verification rules move pass rate when the tasks have hidden tests (i.e., the E3d null was not just a ceiling artifact).
- Evidence that a vector/semantic index beats grep+LSP on repo-scale Rust tasks.
- Evidence that a large, LLM-generated AGENTS.md improves success when measured against a short human-written TOC.

---

## 12. Sources

| ID | Source | Type | Confidence | Supports |
|---|---|---|---|---|
| S1 | Yang et al., *SWE-agent: Agent-Computer Interfaces Enable Automated Software Engineering*, arXiv:2405.15793 (NeurIPS 2024). https://arxiv.org/abs/2405.15793 | Paper | MEDIUM | ACI ablations, editor/linter/viewer/search, consolidated actions |
| S2 | Xia et al., *Agentless: Demystifying LLM-based Software Engineering Agents*, arXiv:2407.01489 (FSE 2025). https://arxiv.org/abs/2407.01489 | Paper | MEDIUM | Fixed localize→repair→validate, 32.0%/$0.70, localization failures |
| S3 | *The Organization of Inference: Information, Resource Constraints, and AI Production*, arXiv:2609.20449. https://arxiv.org/abs/2609.20449 | Paper | LOW-MEDIUM | Planning vs direct at 12k/24k; task-informed planning +29.6pp |
| S4 | Aider, *Unified diffs*, 2023-12-21. https://aider.chat/2023/12/21/unified-diffs.html | Engineering blog | MEDIUM | 20%→61% GPT-4 Turbo; 26%→59% GPT-4; edit error deltas |
| S5 | Aider, *SWE-bench Lite*, 2024-05-22. https://aider.chat/2024/05/22/swe-bench-lite.html | Engineering blog | MEDIUM | Repo map identifies correct file 70.3% |
| S6 | Aider, *Edit formats*. https://aider.chat/docs/more/edit-formats.html | Docs | MEDIUM | whole/diff/udiff/editor formats, model-specific defaults |
| S7 | Can Bölük, *The Harness Problem*, 2026-02-12. https://blog.can.ac/2026/02/12/the-harness-problem/ | Blog + benchmark | LOW | 16 models, patch vs str_replace vs hashline; 6.7%→68.3% |
| S8 | *Look Before You Leap: Pre-Action Verification for LLM Agents*, arXiv:2609.11957. https://arxiv.org/abs/2609.11957 | Paper | LOW-MEDIUM | Line ranges 99.1% silent corruption; content anchors ~2%; 1/8,320 misuse |
| S9 | Lindenbauer et al., *The Complexity Trap: Simple Observation Masking Is as Efficient as LLM Summarization for Agent Context Management*, arXiv:2508.21433. https://arxiv.org/abs/2508.21433 | Paper | MEDIUM | Masking +2.6pp/−52.7% cost; hybrid −7% |
| S10 | Anthropic, *Effective Context Engineering for AI Agents*, Sep 2025. https://www.anthropic.com/engineering/effective-context-engineering-for-ai-agents | Engineering post | MEDIUM | Context rot, compaction, tool clearing, notes, subagents 1–2k return |
| S11 | Anthropic, *How we built our multi-agent research system*, Jun 2025. https://www.anthropic.com/engineering/multi-agent-research-system | Engineering post | MEDIUM-HIGH | +90.2%, 15× tokens, 80% variance, fan-out rules, poor fit for coding |
| S12 | Anthropic, *Building Effective Agents*, Dec 2024. https://www.anthropic.com/engineering/building-effective-agents | Engineering post | MEDIUM | Workflow patterns, evaluator-optimizer, deterministic tools |
| S13 | Anthropic, *Harness design for long-running application development*, Mar 2026. https://www.anthropic.com/engineering/harness-design-long-running-apps | Engineering post | MEDIUM | Planner/generator/evaluator; self-evaluation bias; cost/quality |
| S14 | Cognition, *Don't Build Multi-Agents*, Jun 2025. https://cognition.com/blog/dont-build-multi-agents | Engineering post | MEDIUM | Share full traces; implicit decisions; single-threaded + compression |
| S15 | Anthropic, *Best practices for Claude Code*. https://code.claude.com/docs/en/best-practices | Docs | MEDIUM | Verification as #1 lever; Explore→Plan→Code→Commit; stop hook |
| S16 | OpenAI, *Harness Engineering: Leveraging Codex in an Agent-First World*, Feb 2026. https://openai.com/index/harness-engineering/ | Engineering post | MEDIUM | AGENTS.md TOC, docs/ system of record, linters with fixes, review loops |
| S17 | Hong et al., *Context Rot: How Increasing Input Tokens Impacts LLM Performance*, Chroma, Jul 2025. https://research.trychroma.com/context-rot | Technical report | MEDIUM | 18 models degrade; distractors; LongMemEval focused vs full |
| S18 | *AgentLens: Revealing The Lucky Pass Problem in SWE-Agent Evaluation*, arXiv:2605.12925. https://arxiv.org/abs/2605.12925 | Paper | MEDIUM | 10.7% lucky passes; 0.5–23.2%; up to 5 rank shifts |
| S19 | *Coherence Collapse: Diagnosing Why Code Agents Fail After Reaching the Right Code* (TRAJEVAL), arXiv:2603.24631. https://arxiv.org/abs/2603.24631 | Paper | MEDIUM | 60–69% correct-function failures; checkpoint recovers 5/5 |
| S20 | *Termination Lag: Coding Agents Solve Early but Stop Late*, arXiv:2611.14960. https://arxiv.org/abs/2611.14960 | Paper | MEDIUM | 38–82% first-edit correct; 35–60% steps after; 1–8% self-undo |
| S21 | *Done, But Still Working: Anytime Evaluation of When Coding Agents Should Stop*, arXiv:2611.22901. https://arxiv.org/abs/2611.22901 | Paper | MEDIUM | ~6,000 runs; 23% stop rule fails non-inferiority |
| S22 | *The SWE-Bench Illusion: When State-of-the-Art LLMs Remember Instead of Reason*, arXiv:2506.12286. https://arxiv.org/abs/2506.12286 | Paper | MEDIUM | 76% vs 53% file localization; 35% vs 18% function recreation |
| S23 | *Coding Agents Have Converged: Why the SWE-bench Leaderboard Can No Longer Order Its Top Entries*, arXiv:2609.17394. https://arxiv.org/abs/2609.17394 | Paper | MEDIUM | Scaffold range 29.8pp; no adjacent top-30 separation; power |
| S24 | *SWE-rebench: An Automated Pipeline for Task Collection and Decontaminated Evaluation*, arXiv:2505.20411. https://arxiv.org/abs/2505.20411 | Paper | MEDIUM | Fresh tasks; multiple runs; contamination inflation |
| S25 | *Decentralized Multi-Agent Coordination and Communication in Shared Codebases* (ParallACT), arXiv:2611.00314. https://arxiv.org/abs/2611.00314 | Paper | LOW-MEDIUM | 62% vs 16% contradictory; 98% merge conflicts |
| S26 | *Claim Plane: Reliability Gains and the Limits of Selective Concurrency for Parallel Coding Agents*, arXiv:2608.00947. https://arxiv.org/abs/2608.00947 | Paper | LOW | 23.3%→50%, 96.7% serialized |
| S27 | *Is Grep All You Need? How Agent Harnesses Reshape Agentic Search*, arXiv:2605.15184. https://arxiv.org/abs/2605.15184 | Paper | MEDIUM-LOW | Retrieval × harness × delivery; ~16pp harness shift |
| S28 | *Same Simulation, Different Evidence: Where Retrieved Tool Output Costs LLM Agents Accuracy*, arXiv:2610.26836. https://arxiv.org/abs/2610.26836 | Paper | LOW | Inline vs file-based; GPT-5.2 −9.4pp |
| S29 | *Harness Engineering: Anatomy, Architecture, and Evolution of Coding Agents*, arXiv:2609.00006; *Inside the Scaffold*, arXiv:2604.03515. https://arxiv.org/abs/2609.00006 | Source-code survey | LOW-MEDIUM | 11 harnesses; grep vs repo map; edit formats; compaction |
| S30 | *SWE-Bench Pro: Can AI Agents Solve Long-Horizon Software Engineering Tasks?*, arXiv:2509.16941. https://arxiv.org/abs/2509.16941 | Paper | MEDIUM | 1,865 problems, 107 lines/4 files, <25% pass@1 |
| S31 | *Terminal-Bench: Benchmarking Agents on Hard, Realistic Tasks in Command Line Interfaces*, arXiv:2601.11868. https://arxiv.org/abs/2601.11868 | Paper | LOW-MEDIUM | 89 tasks; model > scaffold on that benchmark |
| S32 | *mini-SWE-agent*. https://mini-swe-agent.com/latest/ | Project | MEDIUM | ~100-line bash-only agent >74% Verified; simple harnesses suffice for strong models |
| S33 | Anthropic, *Writing effective tools for agents — with agents*, Sep 2025. https://www.anthropic.com/engineering/writing-tools-for-agents | Engineering post | MEDIUM | Fewer consolidated tools, namespacing, meaningful context, token efficiency |
| S34 | OpenAI Codex cookbook / AGENTS.md mechanics. https://learn.chatgpt.com/cookbook/examples/codex/iterating-development-workflows-with-codex | Docs + secondary | LOW | AGENTS.md conventions, PLANS.md, build logs |
| S35 | SWE-Bench+ audit (Aleithan et al., 2024) and Yu et al. (2025) weak-test re-adjudication; 6.2pp inflation from arXiv:2503.15223. Secondary summaries | Secondary | LOW-MEDIUM | 32.67% solution leakage; 31.08% weak tests; 6.2pp inflation; 29 ranking changes |
| S36 | JetBrains Diff-XYZ (secondary summary). See S29 | Paper summary | LOW-MEDIUM | Best edit format is model/task dependent |
| S37 | Claude Code reverse-engineering analyses (leaked source, 2026). https://github.com/louisyeaaah/claude-code-re | Secondary | LOW | TodoWrite→Task tool, subagent output contract, plan-mode claim |
| S38 | *Self-deceptive debugging* / EGSS, ACL 2026 (secondary summary). https://aclanthology.org/2026.acl-long.1359.pdf | Paper summary | LOW | Agents pass superficial tests, accept wrong patches |
| S39 | CodeMonkeys, Trae Agent, TEX (test-time scaling). arXiv:2501.14723, 2507.23370, 2610.27290 | Papers | LOW-MEDIUM | Best-of-N/patch selection gains; cost and diminishing returns |
| S40 | SWE-bench Verified leaderboard snapshot, late 2025 (secondary). https://www.swebench.com/ | Leaderboard | LOW | Opus 4.5 74.4%, Gemini 3 Pro 74.2%, GPT-5.2 71.8% |
| S41 | oh-my-pi issue #16000, read-before-write / hashline anchor audit (2026). https://github.com/can1357/oh-my-pi/issues/16000 | Issue report | LOW | 73/108 anchor rejections came from bash-viewed files; stale tags |

---

*End of research. The file is intentionally opinionated: ranks 1–5 are the recommended roadmap core, ranks 11–15 are conditional or do-not-build, and every "rejected" E3 result should be re-tested on the harder suite before it is treated as settled.*
