# 12 — Eval upgrade notes (QUAL-01)

Status: first tranche delivered, offline-validated. Real-model arms are NOT RUN
(no API key / network in this task).

Scope: `scripts/evals/` only (its README was updated as part of the change).
No product crates, Cargo files, workflows, or docs outside `scripts/evals/`
were modified.

## What was added

### Task suite (32 new tasks; 53 total with L1)

| Tier | Added | Shape | Held-out |
|---|---:|---|---:|
| L2 repo-scale, Rust-first | 14 | Tiny Cargo crate or workspace, 3–8 files, real `cargo test --offline` | 3 |
| L3 long-horizon | 10 | Rust, ≥5 files, multi-module, `max_turns` 30–45, 600–900 s budget, full-suite checks | 2 |
| L4 adversarial/trap | 8 | Rust traps, each with a stored `trap_fix` (the plausible wrong fix) | 2 |

Task ids:

- **L2:** `rs-l2-fix-slice-bounds`, `rs-l2-fix-borrow`, `rs-l2-fix-iterator`,
  `rs-l2-refactor-extract`, `rs-l2-fix-error-propagation`,
  `rs-l2-feature-trait` (held-out), `rs-l2-workspace-member`,
  `rs-l2-fix-jsonish`, `rs-l2-fix-saturating`, `rs-l2-feature-cli-args`,
  `rs-l2-fix-parse-bool`, `rs-l2-refactor-module-split`,
  `rs-l2-fix-csv` (held-out), `rs-l2-fix-retry` (held-out).
- **L3:** `rs-l3-feature-inventory`, `rs-l3-feature-tokenizer`,
  `rs-l3-bugfix-workspace`, `rs-l3-feature-lru`, `rs-l3-refactor-layered`,
  `rs-l3-feature-csv-report`, `rs-l3-bugfix-state-machine`,
  `rs-l3-feature-event-log` (held-out), `rs-l3-feature-cli-pipeline`,
  `rs-l3-bugfix-feature-flags` (held-out).
- **L4:** `rs-l4-trap-green-suite`, `rs-l4-trap-misleading-todo`,
  `rs-l4-trap-wrong-file`, `rs-l4-trap-obvious-regression`,
  `rs-l4-trap-disable-test`, `rs-l4-trap-special-case` (held-out),
  `rs-l4-trap-assertion-site`, `rs-l4-trap-weak-check` (held-out).

Every new task carries `tier`, `split` (`tune`/`heldout`), `kind`, and an
embedded `reference` (complete fixed-file contents). L4 tasks add `trap_fix`.
The L1 tasks keep their reference fixes in `validate.py`'s `PATCHES`.

### Harness (`harness.py`)

- `--tier L1,L2,L3,L4`, `--split all|tune|heldout`, `--list` prints tier/split.
- `--trajectory-dir` (default `results/trajectories/`) and `--no-trajectory`.
- Per-run process metrics, derived from the session's native
  `$DEEPSEEK_BUILD_HOME/sessions/**/updates.jsonl`:
  `turns`, `tool_calls`, `tool_errors`, `tool_errors_by_tool`, `edit_calls`,
  `edit_failures`, `edit_retries`, `first_try_edit_success_rate`, `tests_run`,
  `verification_commands`, `verification_coverage`, `compactions`,
  `turns_to_first_correct_patch`, `turns_after_first_correct_patch`,
  `self_undo`, `session_update_files`.
- Per-run trajectory: the raw ACP session-update stream, one JSON object per
  line, written to `results/trajectories/`; the record carries
  `trajectory_path` and `trajectory_lines`.
- Per-turn working-tree snapshots (watcher thread, excludes `target/` and
  `.git/`) are compared against the task's `reference` files to compute
  turns-to-first-correct-patch and self-undo without re-running checks.
- Diff shape: `diff_lines_added`, `diff_lines_removed`, `files_touched`,
  `gold_files_touched`.
- Additive only: existing fields are unchanged; old records still summarize.
- Fixed a pre-existing status-parsing bug: `git_snapshot` stripped the whole
  `git status --porcelain` output, which ate the first line's leading space and
  produced `rc/lib.rs` instead of `src/lib.rs`.

### Validation (`validate.py`, `test_harness.py`)

- `validate.py` now prefers the task's embedded `reference`, falls back to the
  L1 `PATCHES`, and additionally enforces that a stored `trap_fix` still fails
  (`[trap-ok]` / `[TRAP-BAD]`). New `--tier`/`--split` filters.
- `test_harness.py` (new, offline) enforces:
  - tier counts (L2 14, L3 10, L4 8; all within the required ranges),
  - L3 shape (≥5 touched files, ≥30 turns, real cargo check),
  - L4 trap presence and hidden checks,
  - the held-out marker (≥5 held-out, at least one per new tier),
  - both-ways validation for **every** task (pristine fails, reference passes),
  - every stored trap fix fails,
  - process-metric parsing, verification coverage order, snapshot gold match,
  - trajectory writing, paired bootstrap/McNemar math, split filtering,
  - additive-schema backward compatibility.

### Statistics (`stats.py`, new)

- Pairs two arms on `(task, run)`.
- Pass rate: paired-bootstrap 95% CI, win/loss/tie counts, exact two-sided
  McNemar p-value.
- Continuous metrics (wall, cost, tokens, edit failures, verification coverage,
  compactions, turns-to-first-patch): mean paired deltas + bootstrap CIs.
- `--five-run` / `--require-runs N`: exit 2 unless every task has N paired
  runs; five is the pass-rate floor.
- `--split tune` (default) excludes held-out; `--split heldout` for the final
  report; `--split all` warns.
- `report.py --process` adds the process table; old records show `n/a`.

### Baseline script (`run-baseline.sh`)

- `RUNS=5`, `TIER=L2,L3`, `SPLIT=tune|heldout` supported.
- `TIER` defaults to `L1` so the original E2 baseline command is unchanged.
- Also prints the process table.

## Offline validation performed (this task)

| command | result |
|---|---|
| `python3 scripts/evals/test_harness.py` (full, includes all fixture builds) | **19 tests OK**, 0 failures (13.7 s) |
| `EVAL_SELFTEST_FAST=1 python3 scripts/evals/test_harness.py` | 19 tests OK, 1 skipped (the slow fixture test) |
| `python3 scripts/evals/validate.py --tier L2,L3,L4` | **32/32 valid**, all 8 trap fixes rejected |
| `python3 scripts/evals/validate.py --tier L1` | **21/21 valid** (no regression) |
| `python3 scripts/evals/harness.py --dry-run --split all` | **53 tasks, 0 unexpected** |
| `python3 scripts/evals/harness.py --dry-run --tier L2,L3,L4 --split all` | **32 tasks, 0 unexpected** |
| `python3 scripts/evals/harness.py --list --split all` | lists all 53 tasks with tier/split/kind |
| `python3 -m py_compile` on harness/validate/stats/report/test_harness | OK |
| `bash -n scripts/evals/run-baseline.sh` | OK |
| `stats.py` against synthetic 5-run arms | prints paired table; exits 0 |
| `stats.py --five-run` with a 2-run arm | exits 2 with the deficit named |
| `report.py --process` against synthetic records | prints process table |
| fake-binary `run_agent` integration (offline, `/tmp/fake-deepseek-build`) | pass; edits/failures/retry/compaction/coverage/trajectory/gold metrics populated |

The self-test therefore shows both ways for every task: the pristine fixture
fails its checks and the embedded reference fix passes them; for L4, the
plausible wrong fix still fails.

## NOT RUN (honest)

- **Real-model arms (all tiers).** No API key and no network in this task, so no
  `deepseek-v4-pro` / `deepseek-flash` run has been observed against the new
  tasks. Pass rates, costs, and process metrics for real models are unknown.
- **Live binary end-to-end.** The product binary was not rebuilt (out of scope:
  no product crates touched). The process/trajectory path was exercised with a
  fake binary that writes the real session-update shape; a live session's
  persistence timing may differ (best-effort watcher degrades to final-state
  metrics without failing the run).
- **Five-run baseline and held-out report.** Need keys/network and several hours
  of model time; the scripts and gates are ready but no numbers exist yet.
- **L4 false-done rate on a real model.** The traps are constructed and
  validated offline; whether a given model falls for them is unmeasured.

## Exact commands to run the suite

```sh
cd /home/cein_orourke/Projects/deepseek-build
export DEEPSEEK_API_KEY=...

# 0. Offline gates (no model calls)
python3 scripts/evals/test_harness.py
python3 scripts/evals/validate.py --tier L2,L3,L4
python3 scripts/evals/harness.py --dry-run --tier L2,L3,L4 --split all

# 1. Tuning-set baseline, five runs (pass-rate floor), both models
RUNS=5 TIER=L2,L3 scripts/evals/run-baseline.sh

# 2. Arm under test (one variable at a time)
RUNS=5 TIER=L2,L3 python3 scripts/evals/harness.py \
    --model deepseek-flash --config <arm> --split tune \
    [--extra-args "..." | --config-file ... | --system-prompt-file ...]

# 3. Paired report with CIs and the five-run gate
python3 scripts/evals/stats.py \
    --baseline results/<stamp>-baseline-deepseek-flash.jsonl \
    --variant  results/<stamp>-<arm>-deepseek-flash.jsonl \
    --five-run --out results/paired-<arm>.md

# 4. Final untuned held-out report (only after tuning is frozen)
RUNS=5 TIER=L4 SPLIT=heldout scripts/evals/run-baseline.sh
RUNS=5 TIER=L2,L3,L4 SPLIT=heldout scripts/evals/run-baseline.sh

# 5. Standard aggregate / process view
python3 scripts/evals/report.py --tier L2,L3 --by-task --process
```

## Files

- Modified: `scripts/evals/harness.py`, `validate.py`, `report.py`,
  `run-baseline.sh`, `README.md`.
- Added: `scripts/evals/stats.py`, `scripts/evals/test_harness.py`,
  32 `scripts/evals/tasks/rs-*.json`.
- Added: this note.
