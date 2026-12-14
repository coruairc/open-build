# scripts/evals — DeepSeek eval harness (Phase E, QUAL-01)

Self-contained coding tasks with **automatic pass/fail**, run against a
`deepseek-build` binary, recording pass/fail, wall time, tokens, cache hit rate,
reasoning tokens, estimated cost, process metrics, and a per-run trajectory.

Nothing here talks to the network itself; it only launches the binary, which
talks to the configured provider. Every check is offline (`cargo --offline`,
`python3`, `sh`).

## Layout

```
scripts/evals/
  harness.py        # run tasks against a model/config, append JSONL records
  report.py         # aggregate records; --process prints the process table
  stats.py          # paired arm comparison: bootstrap CIs, McNemar, five-run gate
  validate.py       # both-ways task validation (pristine fails, reference passes,
                    #   and a stored trap_fix still fails)
  test_harness.py   # offline self-test for the suite and the harness code
  run-baseline.sh   # baseline: both models, N runs, TIER/SPLIT selectable
  experiment.py     # one-variable E3 run + automatic baseline comparison
  prompts/          # candidate system prompts for E3a
  tasks/*.json      # 53 task definitions (21 L1 + 14 L2 + 10 L3 + 8 L4)
  results/*.jsonl   # one JSON line per run (append-only, gitignored)
  results/trajectories/*.jsonl  # per-run session-update trajectories (gitignored)
```

## Tiers (QUAL-01)

| Tier | Count | Shape | Purpose |
|---|---|---|---|
| L1 | 21 | 1–3 files, Python/shell (regression guard) | Fast cost/regression checks |
| L2 | 14 | Rust crate or tiny workspace, 3–8 files, real `cargo test` | Repo-scale coding quality |
| L3 | 10 | Rust, ≥5 files, multi-module, `max_turns` ≥ 30, 5-minute+ budget | Planning, context, verification |
| L4 | 8 | Rust traps: green visible suite, misleading TODO, wrong file, shared-helper regression, `#[ignore]` temptation, hard-coded example, assertion-site misdirection, exit-status-only check | Lucky-pass / false-done detection |

The held-out set is marked in the task files with `"split": "heldout"`:
3 L2, 2 L3, and 2 L4 tasks (7 total). **Do not tune on them.** They exist for
the final paired report (`stats.py --split heldout`). Tasks without a `split`
field predate the tiered suite and count as `tune` (L1 regression).

`kind` is one of `feature`, `bugfix`, `refactor`.

L3 tasks also set `"plan_expected": true` as prompt-shape metadata (their
prompts ask for a plan, full-suite verification, and a fix loop). It is not
enforced by the harness; process metrics measure whether verification actually
happened.

## Quick start

```sh
# The key is read from the environment only; it is never printed or recorded.
export DEEPSEEK_API_KEY=...

# Offline validation of every fixture (no model calls):
python3 scripts/evals/harness.py --dry-run --tier L2,L3,L4 --split all
python3 scripts/evals/validate.py --tier L2,L3,L4     # both ways + trap fixes
python3 scripts/evals/test_harness.py                 # full offline self-test

# One task, one model:
python3 scripts/evals/harness.py --tasks rs-l2-fix-parse-bool --model deepseek-flash

# L1 regression baseline (same as the original E2 command):
scripts/evals/run-baseline.sh

# The five-run L2/L3 baseline (QUAL-01 floor for a pass-rate claim):
RUNS=5 TIER=L2,L3 scripts/evals/run-baseline.sh

# Final held-out report (after all tuning is frozen):
RUNS=5 TIER=L4 SPLIT=heldout scripts/evals/run-baseline.sh

# Paired comparison with 95% CIs and the five-run gate:
python3 scripts/evals/stats.py \
    --baseline results/<stamp>-baseline-deepseek-flash.jsonl \
    --variant  results/<stamp>-<arm>-deepseek-flash.jsonl \
    --five-run --out results/paired.md
```

A run gets a fresh scratch repo (fixture files, `git init`) and a fresh `$HOME`,
so runs never contaminate each other or your real config. Scratch dirs are
removed unless `--keep-work` is passed.

## Task format

```json
{
  "id": "rs-l2-fix-example",
  "tier": "L2",
  "split": "tune",
  "kind": "bugfix",
  "summary": "one line",
  "prompt": "what to tell the agent",
  "files": { "Cargo.toml": "…", "src/lib.rs": "…" },
  "reference": { "src/lib.rs": "…complete fixed file…" },
  "trap_fix": { "src/lib.rs": "…L4 only: the plausible wrong fix…" },
  "init_git": true,
  "timeout_s": 420,
  "max_turns": 15,
  "fails_before": true,
  "checks": [
    {"type": "command", "cmd": ["cargo", "test", "--offline", "--quiet"]},
    {"type": "file_contains", "path": "src/lib.rs", "text": "pub fn add"}
  ]
}
```

Check types: `command` (exit code, optional `expect_stdout_contains`),
`file_contains`, `file_not_contains`, `file_absent`, `file_exists`,
`file_matches`.

`reference` is the complete reference fix; it is what `validate.py` applies to
show the checks can pass, and what the harness compares per-turn snapshots
against for `turns_to_first_correct_patch`. L4 tasks additionally store
`trap_fix`: the obvious/plausible wrong fix, which must still fail the checks.

The original L1 tasks keep their reference fixes in `validate.py`'s `PATCHES`;
new tasks embed `reference` so the task file is self-contained.

Add a task by dropping a file in `tasks/`, then run:

```sh
python3 scripts/evals/validate.py --tasks <id>   # both ways + trap
python3 scripts/evals/test_harness.py            # suite invariants + both ways
```

## Process metrics and trajectories (QUAL-01)

Every record keeps its existing fields and adds:

| field | meaning |
|---|---|
| `tier`, `split`, `kind` | task metadata |
| `process_metrics_available` | a session update stream was found |
| `turns` | `turn_completed` events (falls back to `num_turns`) |
| `tool_calls`, `tool_errors`, `tool_errors_by_tool` | tool activity from the session stream |
| `edit_calls`, `edit_failures`, `edit_retries` | failed applies/search-replaces, and retries on the same path |
| `first_try_edit_success_rate` | successful edit calls / all edit calls |
| `tests_run`, `verification_commands` | commands matching the project-check patterns |
| `verification_coverage` | a check ran after the last edit (or there were no edits) |
| `compactions` | compaction checkpoints |
| `turns_to_first_correct_patch` | first per-turn snapshot whose gold files equal `reference` |
| `turns_after_first_correct_patch` | termination lag after the first correct patch |
| `self_undo` | a later state no longer matched `reference` after an earlier match |
| `diff_lines_added`, `diff_lines_removed`, `files_touched`, `gold_files_touched` | diff shape |
| `trajectory_path`, `trajectory_lines` | per-run trajectory file |

The source is the session's native `updates.jsonl` under the run's scratch
`$OPEN_BUILD_HOME/sessions/`, plus per-turn working-tree snapshots taken by
a watcher thread. Snapshots and the session store are best-effort: if the
binary does not persist a session, the process fields are `null` with
`process_metrics_available: false` and the run still scores normally.

Trajectories are written to `results/trajectories/` by default (one JSON object
per line, the native ACP session-update stream). Disable with
`--no-trajectory`; process metrics are still recorded.

`report.py --process` aggregates the process table. Old records without the new
fields summarize to `n/a`, so the JSONL schema stays backward compatible.

## Paired statistics and the five-run floor

`stats.py` pairs two arms on `(task, run)` — the same task and run index in both
arms — and reports:

- pass rate with a paired-bootstrap 95% CI, win/loss/tie counts, and the exact
  two-sided McNemar p-value over discordant pairs;
- mean paired deltas and 95% bootstrap CIs for wall time, cost, tokens, edit
  failures, verification coverage, compactions, and turns to first correct
  patch.

`--five-run` (alias for `--require-runs 5`) fails with exit 2 unless every task
in both arms has at least five runs. Five runs is the minimum for a pass-rate
claim; three is still useful for cost. `--split tune` (the default) excludes
held-out tasks; `--split heldout` is the final report; `--split all` warns
because it mixes them.

## Experiment discipline (spec E3)

Change **one variable at a time**; keep a change only if pass rate or cost
improves on the same tasks and runs. Every experiment — including its failures —
is recorded in `docs/TUNING.md` with its measured delta. Candidate variables:

- a shorter DeepSeek-specific system prompt and tool descriptions
- file edit format
- reasoning effort policy and Flash→Pro escalation
- a verification loop after edits

The prompt itself lives in the binary (`crates/codegen/xai-grok-agent/templates/prompt.md`),
so prompt experiments mean rebuilding:

```sh
# edit the template, then regenerate the embedded ciphertext
python3 scripts/encrypt_templates.py
cargo build --release -p xai-grok-pager-bin
BIN=target/release/deepseek-build python3 scripts/evals/harness.py --model deepseek-v4-pro --config short-prompt --runs 3
```

`--config-file` copies a TOML file into the run's `config.toml` under the per-run
`home/` directory (exported as `OPEN_BUILD_HOME`), which is how to vary reasoning effort,
status-line pricing overrides, and so on.
`--extra-args` passes further binary flags (e.g. `--effort low`).
`--system-prompt-file` replaces the whole system prompt via the binary's
`--system-prompt-override`, which is the no-rebuild path for the E3a prompt
experiments (the tool definitions are unchanged; only the prompt text varies).
`--rules-file` passes a file's contents as `--rules`, which appends to the
system prompt (the E3d verification-loop path).

Run a variant and get the baseline comparison in one command:

```sh
python3 scripts/evals/experiment.py --name effort-low --model deepseek-v4-pro \
    --extra-args "--effort low"
python3 scripts/evals/experiment.py --name short-prompt --model deepseek-v4-pro \
    --system-prompt-file scripts/evals/prompts/short-deepseek.md
python3 scripts/evals/experiment.py --name verify-loop --model deepseek-v4-pro \
    --rules-file scripts/evals/prompts/verify-loop.md
```

## Notes

- `estimated_cost_usd` in the binary's `--output-format json` result is a local
  peak-rate estimate; the harness falls back to a provider-reported
  `total_cost_usd` when the estimate is absent.
- Runs record the binary path/hash, config/prompt hashes, extra args, and exit
  code, so mixed experiments remain distinguishable in `results/`.
- The API key is scrubbed from recorded errors; the harness never writes the
  key to disk.
- `verification_coverage` classifies commands by pattern (`cargo test/check/
  clippy/build`, `pytest`, `unittest`, `npm/yarn/pnpm test`, `go test`,
  `make/just`, `tsc`, `mypy`, `ruff`, shell test scripts). The command text is
  kept in the record so a consumer can re-classify.
